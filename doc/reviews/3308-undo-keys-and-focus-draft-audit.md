# Review 3308 — Undo, keys and focus: the draft of round 3301

2026-12-25. A read-only audit of the draft that answers review 3298 (ADRs 10106 to 10112), laid on `1610b5ded`, by a reader who did not
write it. It was worked in the worktree `pdf-viewer-audit3308`. Nothing was built or run: the findings rest on the code read, and each
names the test a fix round writes first.

Findings: [findings.json](3308-undo-keys-and-focus-draft-audit/findings.json). **0 high, 4 medium, 8 low.**

| id | severity | what | whose | group |
|---|---|---|---|---|
| 3308-C01 | medium | After an undo a commit's script asks again, and the answer throws away everything there was to redo | draft | G1 |
| 3308-C02 | medium | A button's question that waited behind a commit's is undone with the commit, and the last field filled with it | draft | G1 |
| 3308-C03 | medium | In quorra, fill a field, click a box, undo: the field is left typed and not committed | older | G4 |
| 3308-C04 | medium | A box's action runs while the person is still asked whether the box may be turned | draft | G3 |
| 3308-C05 | low | One undo after Space takes back what the box's action set and leaves the box on | draft | G3 |
| 3308-C06 | low | An activation raises `/U` with no `/E` before it, against §12.6.3, and leaves out a hybrid form's `mouseUp` | draft | G3 |
| 3308-C07 | low | Activating a read-only button does nothing and says nothing, where `quorra.h` promises a record | draft | G3 |
| 3308-C08 | low | A reset button activated from a field being typed in is undone with the typing | draft | G3 |
| 3308-C09 | low | A cut is silent where the field's keystroke script rewrites what was entered | older | G2 |
| 3308-C10 | low | A rewritten paste that begins with a line break, after the file's CR, loses a line | draft | G2 |
| 3308-C11 | low | A window that sends CR LF takes a full field past `/MaxLen`; the ADR says a spelling is kept that is not | draft | G2 |
| 3308-C12 | low | A field lying on top of another takes no typing after a Tab where a third covers its middle | draft | G4 |

"Older" is a fault the base has too, which the draft's ADR says is ended.

## Whether the draft may be gated as it stands

**No. C01, C02 and C04 change it first.** C01 loses for good what the base kept. C02 is 3298-C01 again for two questions in a row. C04
gives every key and control an action that does not wait for the reader's own level. C03 belongs with them: without it 3298-C07 is not
closed on the commonest path, though the draft makes nothing worse there. The low ones can follow, C07 best with C04, since both touch
the activation.

## The two that matter most

**3308-C01.** An undo replays the log and the commits' scripts with it. One that asks puts its question again, and the draft counts the
answer as a new act. A new act cuts off what was undone. A person who undoes one step too many, answers the alert that comes up, and
presses Redo finds nothing there. It takes an answer that moves a field.

**3308-C04.** The value and the activation are two commands, and nothing joins them. Where the reader has set filling to `ask`, the
first waits and the second does not.

## The draft's own doubts

1. **`Activate` does more than before.** The whole click is right by §12.5.6.19 and Table 197. The silence, the unchanged contract and
   the missing `/E` are not: C06, C07, C08.
2. **A mark-up in the middle of a typing.** Stands as the ADR states it. A press on the page commits the field first, so few reach it.
   The same stop with a check box in the mark-up's place is C03.
3. **Scripts allowed late with nothing entered.** Stands, a choice with its reason. The same code after an undo is part of C01.
4. **Space on a selected button that may not be turned off.** Stands, a choice the ADR states; the keys are this program's own.
5. **A field covered whole takes no typing.** Stands for that field. "Covered" is measured wrongly: C12.
6. **CR LF that came back as LF.** Right. Table 232 counts the text the field holds, and that text has the one character. The opposite
   direction is C11.
7. **The control handlers have no test.** True, and C04 is in each of them.

## The join with round 3297

`edits-joined-with-3297.rs` was compared with both sides and is right by reading. Every line it drops of 3297's stands in it in another
place. A page added is a step also when it is found by `commit` or by an answer; where the command has logged an entry the page goes with
that entry, as in 3297. `asked` and `logged` are set by the one function both use. It was not compiled. C01 and C02 are in it unchanged.

## What was attacked and held

- **Undo.** An import, a reset or a script's write between the keys and the commit; a reset that ends the typing, after which the stop is
  right; an import held by a print; an answer found in a later command; an entry logged meanwhile.
- **A full field.** CR, LF, CR LF and the two separators over the same text; a deletion in a field that is too full; characters outside
  the basic plane, which count as one and are never split; combs, which take the same path. A cut is said once, and a replay says none.
- **Keys and clicks.** No window sends the activation beside a pointer's press, so no action runs twice. `/A` stands for `/U` by Table 197.
  The commit and `/Bl` come before `/D`, and `/Fo` after it. The walk round a radio set passes twins both ways and ends.
- **The print check.** Text lost outside every raster is refused. The glyphs compared are those whose centres stand in the box, as in
  the read-back. Where they do not name the field's characters the old rule stands, as ADR 10112 says.
- **The C test.** `quorra.h` states no words for the submission's sentence. "this annotation submits" is what a click gets, and it is true
  of a widget, so the change is sound.
- **Quotations** of Table 167, Table 229 bit 26, Table 231 bit 24, §12.5.6.19 and Table 232 are verbatim. The ledger rows gained the names
  of tests that exist. Not true to the code: ADR 10106's row on a turned box (C05) and its sentence on a typing (C03), ADR 10107's on
  every cut (C09) and on spelling (C11).

## Tests

By reading, the new tests are red with their fix taken out, but for these:

- `an_answer_to_a_commit_s_question_is_the_commit_s` passes on both, as the draft says, and so does the second half of
  `what_scripts_allowed_late_set_is_undone_without_the_work_before_it`.
- No test has two answers held by one print. `end_the_step` inside `release_what_the_print_held` can be taken out unseen.
- No test undoes and then answers (C01), queues two acts' questions (C02), or undoes after a turned box (C03, C05).
- No test turns a control of GTK's, Qt's or the C interface's and looks for the action.

## What was read, and what was not

Read whole: `open/edits.rs`, `viewer/scripts.rs`, `view/beside_the_log.rs`, `scripts/events.rs`, `scripts/commit.rs`,
`scripts/keystroke.rs`, `viewer-host/src/form.rs`, `tests/unsaved_mark.rs`, the seven ADRs, `draft.md`, review 3298 and the diffs of
`pdf-model`, `viewer-core`, `viewer-gtk`, `viewer-qt`, `viewer-ffi/src` and `print-windows`' `text_lost`.

In part: `viewer.rs` 347–370, 495–540 and 616–860; `pointer.rs` 40–625; `editing.rs` 330–500 and 1640–1760; `view/fields.rs` 300–720 and
1245–1345; `view/scripts.rs` 590–830; `aiming.rs` 20–276 and 350–581; `window.rs` 80–150; GTK's `access.rs` 240–384; `steps.rs` 1935–2056
and its new test; `check.rs` 175–250; `printed.rs` 36–60 and 200–357; the diff of `field_keys.rs` but its last lines.

Not read: the rest of those files, `Typed`'s use by XFA, the confined windows but for GTK's `filling.rs` diff, how each window holds input
while a question is up, what GTK and Qt do with their controls when the core's focus moves, the .NET host but for its use of
`TextLimits`, the changed `code` lists of the ledger row by row, and the test added to `structure_layout_and_languages.rs`.

## Fix groups

No two share a source file.

1. **G1, the steps of an undo** (C01, C02): `open/edits.rs`, `viewer/scripts.rs`, `viewer.rs` of `viewer-core`, `tests/unsaved_mark.rs`,
   ADR 10106. Round 3297's `edits.rs` is joined here.
2. **G2, what a full field takes** (C09, C10, C11): `view/fields.rs`, `view/scripts.rs`, `view/scripts/keystroke.rs` of `pdf-model`,
   `tests/max_len_model.rs`, ADR 10107.
3. **G3, a widget turned and activated** (C04 to C08): `viewer/pointer.rs` and `command.rs` of `viewer-core`, `form.rs` of `viewer-host`,
   `tests/field_keys.rs`, `window/shown.rs` and `quorra.h` of `viewer-ffi`, ADRs 10108 and 10109. The tests of C05 and C08 are written in
   `unsaved_mark.rs`, which G1 also adds to.
4. **G4, quorra's clicks and its focused field** (C03, C12): `window.rs`, `typing/aiming.rs` and `headless/typing_and_its_field.rs` of
   `viewer-ui`, ADR 10111. The GTK and Qt windows' `access.rs` have C03's order for an assistive technology.
