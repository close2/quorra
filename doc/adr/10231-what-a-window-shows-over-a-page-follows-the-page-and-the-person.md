# 10231 — What a window shows over a page follows the page and the person

Session 3333. Status: **accepted**. Amends ADRs 1786, 1867, 9749. Context: ISO 32000-2 §12.5.1,
§12.7.5.4; round 3324's list of what it saw and did not mend.
Code: `crates/viewer-gtk/src/controls.rs` (`list`, `give_the_keyboard`, `selected_row`),
`crates/viewer-gtk/src/host/react.rs`, `crates/viewer-host/src/loading.rs` (`Look::placed`).
Test: `crates/viewer-gtk/src/host/choice_rows_tests.rs`,
`crates/viewer-gtk/src/host/early_zoom_tests.rs`, `crates/viewer-host/src/loading.rs`.

## The problem

Three things in the GTK window, all older than round 3324.

- **An arrow key on a list box changed nothing.** The list tells the viewer that an arrow is down
  before it says what is selected (ADR 1786). Every answer writes the controls back from the
  document (ADR 9749), so the row the key had just reached was put back to the row before, and that
  one was read and sent.
- **Tab onto a list box put the keyboard on the scroller round it.** The arrows then scrolled the
  page.
- **A zoom before page one was drawn moved the fields and not the page.** The picture put up while
  the page is read was placed where the first frame had been foreseen, whatever had moved since; and
  where there was no picture to put, the last one stayed.

## The decision

- **What is selected is read before anything is told to the viewer.** Not writing back while an
  arrow is down was the other way: a script's change to another field would then wait too.
- **The keyboard goes to the row that is selected**, in view, so the next arrow moves from there; to
  the list where none is, and to what is scrolled where that is no list.
- **The picture of a page being read is placed as every stand-in is**, by where the document says
  the page is, as soon as there is a document to ask. In Qt and in the C interface's window too,
  which place it by the same function. A page with no picture at its size shows none, as in Qt,
  until its first rows are drawn. Scaling the last picture of an unfinished draw was considered: it
  is part of a page, and what is missing from it would look like the page.

## Consequences

- The arrows, Tab and a press are tested for each of §12.7.5.4's four controls by the option the
  document holds afterwards.
- A combo box read its row before it told of the arrow, and was right.
