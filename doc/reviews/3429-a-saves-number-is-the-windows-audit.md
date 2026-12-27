# Review 3429 — A save's number is the window's own

2026-12-27. A read-only audit of `0d411d1e0` (round 3416's item 0, which mends review 3419; 48 files) in the worktree
`pdf-viewer-audit3429`, by a reader who did not write it. Nothing was built and no test was run: every finding rests on the code read,
and names the test a fix round writes first.

Findings: [findings.json](3429-a-saves-number-is-the-windows-audit/findings.json). **0 high, 1 medium, 4 low.**

| id | severity | what | group |
|---|---|---|---|
| 3429-C01 | medium | After a restart a note opened by a click loses its editor, and a field not on the answer's page loses its control | G1 |
| 3429-C02 | low | The Windows window still turns separators into line breaks | G2 |
| 3429-C03 | low | Qt's free text editor writes separators and no-break spaces over | G2 |
| 3429-C04 | low | Two changes at two places while the first still waits lose what lies between them | G2 |
| 3429-C05 | low | An answer to `anticipate` is not heard by the runners of scripts | G3 |

**The patch may be gated as it stands.** No finding is a fault it brings in. C01 is what is left of 3419-C01: better after the patch
than before it, but ADR 10619's title promises more than the code does. C02 and C03 are 3419-C03 in places the mend did not reach.

## The findings

**3429-C01, medium. After a restart a note opened by a click loses its editor, and a field not on the answer's page loses its control.** The patch keeps the file's words out of a control. It does not keep the control. (a) A note's window that a click opened, and that the file does not open itself, is open in the dead worker only: presses are never kept. The new worker's first answer has no such window, so `place_popups` ends the editor although `waits` is true, and gives the keyboard to the page. The list does not open the window again, so the editor does not come back. (b) `place_fields` makes every control anew where the answer names other fields than those that stand. That is so where a button or a script of the document had shown a field, which is not done again. It is so too between two exchanges of the list: 64 commands go at once, and an exchange that ends at a note placed on page 1 answers with page 1, while the person types on page 2. The focused control is taken away, its field is committed early (`commit_gone`, and the commit on leaving), and the new control is built with the value of that answer. In both cases the letters typed next go to the page as its shortcuts and into no field. What was typed before is in the list and is not lost.

*Rule:* ADR 10619: "What was typed stands in its control until the new worker has it"
*Where:* crates/viewer-gtk/src/confined/filling.rs:120-215 (place_fields_by), 301-361 (place_popups); crates/viewer-gtk/src/confined.rs:1735-1769; crates/viewer-host/src/kept_edits.rs:20-24, 78, 1625-1720; crates/viewer-host/src/form/built.rs:106; crates/viewer-core/src/open/edits.rs:779-806.
*Against it:* Tried to refute: `waits` guards the text only (`NoteEditor::follow`); `editor_kept` asks nothing but whether the window is among the answer's. `toggle_popup` writes the view state, and `KeptEdits` sends no press or activation again, by its own module comment. `controls::place` skips an owed field, but `build_all` before it has read `field.value`. quorra-confined holds keys as keys until the list is given and keeps letters from the page (ADRs 10318, 10371), so it is not touched. Older than the patch, which mends the case where the file itself opens the note and the fields are the same. Not high: it needs a worker to die while somebody types, and the list keeps what was typed before.
*Test first:* confined/tests/losing.rs, beside `a_restart_writes_the_files_words_over_nothing_that_was_typed`: the same file without `/Open true`, the window opened by `Command::Activate` on the note, `hello` typed, the worker killed; when the list has been given the editor still stands, and `x` typed at the first answer is in the note. Second: a two-page form, a free text drawn on page 1, then 70 letters one at a time into a field of page 2, the worker killed; the same entry widget stands and has the keyboard at every answer. Mend: place no controls and no windows while the list is owed, only once at its end; and have the list open the window of the note being typed into.

**3429-C02, low. The Windows window still turns separators into line breaks.** Review 3419's C03 is mended for Qt and stands in the Windows host. A field of several lines is shown with `ReplaceLineEndings("\r")`, which by .NET's documentation takes U+2028, U+2029, U+0085 and U+000C for line ends as well as CR and LF. A key then sends the whole text by `quorra_window_set_field_text`. `Window::set_field_text` lays it over the value with `typed_over`, which returns the text as it is where the value has no U+0000. So one letter typed anywhere writes a carriage return for every separator of the value.

*Rule:* ISO 32000-2 §7.9.2.2.1: "UTF-16BE and UTF-8 can encode all Unicode characters."
*Where:* hosts/windows/Quorra.App/Controls.cs:373-388, 483-523; crates/viewer-ffi/src/window/shown.rs:119-141; crates/viewer-host/src/c_text.rs:43-68, 76-102.
*Against it:* Tried to refute: `with_its_breaks` is called from viewer-qt alone. It would not serve as it is, since it gives a separator back for a line feed and this control has a carriage return. The Windows note has no editor (ADR 10546). `ReplaceLineEndings`' list is from .NET's documentation as remembered; the host was not run. Older than the patch.
*Test first:* viewer-ffi, window/in_order_tests.rs: a multi-line field whose /V is <FEFF0061202800622029>; `set_field_text("t", "a\rb\rc")` leaves `a U+2028 b U+2029 c`. Mend: give the separators back in `set_field_text`, for a carriage return and a line feed alike, so that every C caller has it.

**3429-C03, low. Qt's free text editor writes separators and no-break spaces over.** A free text annotation is edited in `QInputDialog::getMultiLineText`. Its text comes back through `toPlainText`, which answers a no-break space as a space and U+2028 and U+2029 as line feeds. `set_free_text` sends that on as it is. OK pressed with one letter added, or with nothing changed, so rewrites each of them in the annotation's /Contents. The note's and the field's editors were mended by ADRs 10547 and 10619; this one was not.

*Rule:* ISO 32000-2 §7.9.2.2.1: "UTF-16BE and UTF-8 can encode all Unicode characters."; ADR 10547: "Qt's editors are read with `toRawText`"
*Where:* crates/viewer-qt/cpp/window.cpp:3864-3880; crates/viewer-qt/src/host/annotating.rs:157-163.
*Against it:* Tried to refute: GTK's and the C interface's free text lay the answer over the text they gave; `Host::set_free_text` drops the text it held (`Some((annotation, _))`). That the dialog reads with `toPlainText` is Qt's source as remembered; it was not run. Older than the patch.
*Test first:* window_checks.rs: a free text whose /Contents is <FEFF006100A0006220280063>, its editor accepted with `d` added; `Query::FreeTextAt` answers `a U+00A0 b U+2028 cd`. Mend: a dialogue of this program's own with a QPlainTextEdit read by `typedIn`, and `with_its_breaks` against the text held in `free_text`.

**3429-C04, low. Two changes at two places while the first still waits lose what lies between them.** Qt and the C window compare what was typed with the viewer's last answer and not with what they sent last. While a change waits, behind a page's read or a print job, that answer is the value before it. A letter at the beginning and then one at the end differ from it at both ends, so nothing is given back: every separator between them is sent as a line feed (Qt), and every U+0000 as U+001A (C). GTK keeps the text its control stands for and moves it at each key, so it has no such gap.

*Rule:* ISO 32000-2 §7.9.2.2.1: "UTF-16BE and UTF-8 can encode all Unicode characters."; ADR 10619: "Those before and behind what the person changed are the document's own characters"
*Where:* crates/viewer-qt/src/host/forms.rs:168-175; crates/viewer-qt/src/host/notes.rs:22-30; crates/viewer-ffi/src/window/shown.rs:128-135.
*Against it:* Tried to refute: an edit passes what only moves the view (`works_on_the_document`), so it waits behind a click, a turn that may act, or a print job. A print job can stand for minutes, and C04 of review 3419 is about just that wait. With the first change answered before the second key the result is right.
*Test first:* viewer-ffi, window/in_order_tests.rs, after `something_waits`: value `A U+0000 B U+0000 C`; `set_field_text` with `xA U+001A B U+001A C`, then with `xA U+001A B U+001A Cy`; when both are carried out both U+0000 are there. The same in viewer-qt with U+2028. Mend: compare with the last text sent for that field or note while its change waits, as GTK's `Held::text` does.

**3429-C05, low. An answer to `anticipate` is not heard by the runners of scripts.** There are two `ScriptLevel`s: one in `asked`, which stops events, and one in `scripts`, which stops runs. `caused` tells both of each event. `anticipate` tells only `asked`, through `admit_unprompted`. A worker that says there that a document closed or another opened loses the yes in one and keeps it in the other: its runs go on, and what they show is refused. Saves need no number there, since none is let through.

*Rule:* ADR 10554: "The yes goes when that document closes or another opens in its place."
*Where:* crates/viewer-confined/src/lib.rs:1182-1200, 1372-1383; crates/viewer-confined/src/asked.rs:242-244; crates/viewer-confined/src/window_runners.rs:90-95.
*Against it:* Tried to refute: an honest worker only reads a page in that exchange, so it says neither. Only quorra-confined calls it, once behind each open; at a restart the yes is given before it, by `Reopened`. Low, since a hostile worker gains only that scripts run which the person had allowed. From round 3405 and not from this patch.
*Test first:* viewer-confined, a scripted worker as in asked/tests.rs: at `Ask`, a yes for ONE, then `Closed(ONE)` in the answer to `anticipate`; both levels answer `runs(ONE)` false. Mend: one function for every frame of events, which does the three steps `caused` does.

## The brief's doubts

1. **The save's number: holds.** Walked by hand:
   - *Two saves before the first answer.* Each gets its number as its event is read, in order. `KeptEdits` gives each its place.
   - *Death between the bytes and the word.* Both confined windows write the file and call `kept.saved` in one step, before the word is
     queued. The word goes with the worker, and the list says `OnDisk` at the right place to the new one.
   - *Death after the save's answer but before the frame's.* GTK drops the whole exchange and says that nothing was written, which is so.
   - *A restart with a save waiting.* A `Save` still held is sent behind the list. One that was out is said to be unanswered.
   - *A save nobody asked for, or many.* `admit` lets one through for each asking and drops the rest before a number is given. A worker's
     number given twice makes two of the window's; neither can stand for the other.
   - *Two documents.* The confined windows hold one for each worker. Numbers run for the whole process, so tabs share none.
   - *Print and submission.* They hand over no save. `Written` passes a waiting view move and is held behind a print job in its order.
   - *C.* Its viewer is in the process, so the number is the core's. `quorra_written` names the last one handed over, as the header says.
   - No way was found for a file to get another file's bytes, or for a mark to go off too early. It can stay on too long only where a
     seventeenth save waits, and the next save clears it.
2. **The number on the wire: holds.** 1 to 10 bytes, `u64::MAX` included. A tenth byte above 1, an empty last group, an end that does not
   come and a cut message are each refused by name; no shift or index can panic. There is no second reader: the fuzz seeder writes no save,
   `confined_wire.rs` calls this decoder, and C has a `uint64_t`.
3. **What a new worker is owed: holds for the text, not for the control** (C01). It is given once: the list, then the unanswered exchange,
   then what was typed since. At the end the controls are filled once, but for a field with a newer change held. A script's change to
   another field is shown then. A password control is never written over; one made anew (C01 b) is empty. Qt and C have no worker. That an
   input method's unfinished text is not in the buffer was taken from the toolkits, not run.
4. **U+2028, U+2029, U+0000:** Qt's field and note hold, but for C04. GTK holds. C holds for U+0000 on any page. Windows (C02) and Qt's free
   text (C03) do not. The core writes a separator as it is; `as_written` changes line feeds and CR LF only.
5. **A mask's name: holds.** The most a mask adds is `.mask.png`, nine bytes. Cuts fall on a character. 255 bytes of UTF-8 are never more
   than 255 UTF-16 units, so Windows is served too.
6. **The join: right.** The order of `heard` and `admit` changes nothing, since each has its own level. `arrived` has to be last, so that a
   save that is dropped takes no number and no place among the sixteen. `handle_all` and `handle_each` go through `caused`; `Reopened` is a
   command in such a batch. The relay carries calls and no events. `route` and `cancel_read_ahead` drop theirs. `anticipate` is C05. In
   `viewer-gtk/src/confined.rs` the hunks of 3405 (`in_a_row`, `steps`) and of this patch touch different statements; none was lost.
7. **Tests:** below.

## Tests that see less than they say

By reading, each new test fails without its fix. Three gaps:

- `a_restart_writes_the_files_words_over_nothing_that_was_typed` uses a note with `/Open true`, one page and a short list, so it sees
  neither half of C01.
- The Qt check types one letter at the end, with nothing waiting (C04).
- `SavesNamed`'s arm for a `Written` inside `InAnswerTo` has no test, and no host sends one.

## What the rounds at work must know

- **3416** (the same crates): C01, C02, C03 and C04 are in its files. A new event that hands over a save goes into
  `SavesNamed::arrived`, `Event::save` and `Claim::of`; only the last stops the build when it is forgotten.
- **3425** (`script_level.rs`, `window_runners.rs`, `asked.rs`): C05. If it takes the yes at `Opened`, as 3423-C02 proposes, both levels
  must hear `anticipate`'s answer. `saves.arrived` stays behind `admit`.

## Read and not read

Read whole: the diff of all 48 files; `saves_named.rs`, `saves.rs`, `asked.rs`; viewer-confined `lib.rs` 940-1507; `kept_edits.rs` 1-1930;
GTK's `confined/filling.rs` 90-760; quorra-confined's `typing.rs`; ADRs 10546 to 10550, 10618 and 10619; reviews 3419 and 3423.

Read in part: GTK's `confined.rs` 800-1175 and 1560-1960, `controls.rs` 215-295, 464-640 and 1550-1850, `host/notes.rs` 180-520,
`confined/saving.rs`, `archiving.rs`, `courier.rs`, `annotating.rs`; `window.cpp` 282-335 and 4700-5000; `in_order.rs` 480-640;
`native_window.rs` around the queue; quorra-confined's `exchange.rs` to its hold and release, `worker.rs` 90-260 and 380-567; viewer-ffi's
`session/editing.rs` and `window/shown.rs`; `popup.rs` around `note_says`; `pattern.rs` and `mask_name`; the Windows host's `Controls.cs`
365-400 and 483-560.

Not read: `resume.rs` and `relay.rs` beyond a search; `kept_edits.rs` from 1930 but for some tests; `in_order.rs` before 480; the
in-process GTK window; quorra's own typing; the rest of the Windows host, .NET's interop and `quorra.h` beyond the diff; the macOS and
Windows workers. WinUI's text box itself was not run, so what it makes of a separator in the free text dialogue is not known.

## Fix groups

- G1, a control that stands while a worker is replaced: crates/viewer-gtk/src/confined.rs, crates/viewer-gtk/src/confined/filling.rs, crates/viewer-host/src/kept_edits.rs, crates/viewer-gtk/src/confined/tests/losing.rs.
- G2, separators in the hosts: crates/viewer-host/src/c_text.rs, crates/viewer-ffi/src/window/shown.rs, crates/viewer-ffi/src/window/in_order_tests.rs, crates/viewer-qt/cpp/window.cpp, crates/viewer-qt/src/host/annotating.rs, crates/viewer-qt/src/host/forms.rs, crates/viewer-qt/src/host/notes.rs, crates/viewer-qt/src/host/tests/window_checks.rs.
- G3, one level for scripts: crates/viewer-confined/src/lib.rs.

No two groups share a file.
