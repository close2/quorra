# 9747 — Escape ends the confined GTK window's worker only while a wait is said to be long

Session 3222. Status: **accepted**, built in `crates/viewer-gtk/src/confined.rs`. Context: an audit of the windows; ADRs 0241,
0729, 5069 and 9568; `CLAUDE.md` principle 1.

ADR 0729 gave Escape two meanings and one condition: it ends a draw only while the window says that the draw is long, and clears
the selection otherwise, because a binding that means two things is a guess unless the window has said which. The confined GTK
window kept one meaning, on the ground that it showed no selection. It shows one since ADR 5069. Its abort also costs more than
any other window's: the worker it kills holds the document, and every field filled and annotation drawn since the last save goes
with it. A reader who pressed Escape to put a selection away lost their work.

**Escape has the shared table's meaning here**, and `Waiting::Warned` is read from the sentence the title shows, so the key and
the title cannot disagree.

**The wait is the worker's as well as the drawing thread's.** A page the worker is still interpreting has nothing on the drawing
thread, and with only that thread's clock there would be no way to end a document written to take for ever. A batch out for
longer than `drawing::WARN` is said as a long draw is. In its first second Escape does not end it; that second is what tells the
two meanings apart.

**The sentence says what the key costs here**: the confined viewer ends, with every change not saved.

`quorra-confined` keeps its own rule. It shows no selection, so its Escape has one meaning. That it too drops unsaved edits
is said when it happens (ADR 9568) and is not settled here.
