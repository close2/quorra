# 10619 — What was typed stands in its control until the new worker has it

Status: accepted. Session 3416. Review 3419's C01 and C03 to C06, and review 3429's C01. Builds on ADRs 9743, 10546, 10547 and 10550.

Code: `crates/viewer-host/src/kept_edits.rs` (`fields_owed`, `owes_words_to`, `is_behind`, `looked`), `native_window.rs` (`fields_waiting`),
`in_order.rs` (`held_back`), `c_text.rs` (`with_its_breaks`); `crates/viewer-gtk/src/confined/filling.rs` (`open_the_note_again`);
`crates/viewer-core/src/viewer.rs` (`field_holds`, `note_says`); `crates/pdf-transform/src/pattern.rs`.

## Context

An editor shows what the document says, unless a change to it is still on its way (ADR 10546). The test for "on its way"
asked the batch that is out and the queue behind it. After a worker dies its changes wait in neither: they are in the list
the window keeps, to be made again. The new worker's first answer is the file's own text, so an editor went back to it,
and the next key was sent as the old text with one letter more.

## Decision

**Every place a change can wait is asked**: the batch, the queue, the list a new worker is given, and what a print job
holds back. While a change to a field or a note is in any of them, nothing is written into its control. When the list has
been given and answered, the controls are filled once from the answer.

**The control itself stands as long.** While a new worker is behind, its answers name the fields and the open notes of an
earlier state of the document, so the window makes and removes no control and no note's window from them. A note whose
window a click had opened is closed in the new worker, since clicks are not in the list. The window asks for it to be
opened once the list has been answered, and the editor stands until then.

**The list says where each change was made as the worker had it**: the view of every answer is the view of what is
placed next, whether or not the answer carried a picture of its page (ADR 10620).

**A control that spells every line break as a line feed gives the separators back.** Qt's text editor turns U+2028 and
U+2029 into line feeds. Those before and behind what the person changed are the document's own characters, so they are
themselves again in the value that is committed. A carriage return is not given back: which character ends a line is
this program's to choose when it writes the value.

**The C interface asks the document for the text a caller's string is laid over**, and not only the pages on the screen, so
a U+0000 is kept in a field of any page.

**A name made for an image leaves room for its mask's ending**, so the mask's own name is no longer than a file system
takes.
