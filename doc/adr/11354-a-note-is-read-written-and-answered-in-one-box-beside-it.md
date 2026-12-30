# 11354 — A note is read, written and answered in one box beside it

Status: accepted, 2026-12-30. Builds points 2 and 3 of ADR 10829. Replaces the typing of ADRs 1726, 1739 and 1770 in the windows that hold their document themselves. Clauses: ISO 32000-2
§12.5.6.2, §12.5.6.3, §12.5.6.4, §12.5.6.14. Code: `crates/viewer-host/src/noting.rs`, `crates/viewer-host/src/noting/`, `crates/viewer-gtk/src/host/noting.rs`, `crates/viewer-qt/cpp/noting.cpp`,
`crates/viewer-ui/src/chrome/noting.rs`, `crates/viewer-ui/src/bin/quorra/noting.rs`.

## The question

The core made notes, answers and states, and no window sent them. A note's words were typed letter by letter into the popup the document places, which may lie half outside the window, is as small as its
file says, and has no button. Every letter was a step of its own to undo.

## Decision

1. **One box per document, and it stands for the popup of its comment.** It says who wrote, when and what, the states and the answers under what they answer, and has *Reply*, *Done*, *Change* and
   *Close*. A click that opens a comment's popup puts it up, a press on an open popup does, and so does *Enter* on the comment the tab key found. All of what it says and does is
   `viewer_host::noting`'s; a window builds the controls.
2. **It lies whole in the window**, beside its comment and never over it where there is room on either side. In a narrow window it is as wide as the window has room; what is too long is scrolled inside.
3. **What is typed is a draft, and keeping it is one step.** Ctrl and *Enter* keep, a click beside the box keeps, and either sends one edit: one step to undo, one line in *What I Changed*, one thing that
   comes back after a crash. An empty box leaves no note.
4. **Escape writes nothing and loses nothing.** ADR 10829 says that it leaves, ADR 11126 that nothing one typed is lost. The words wait in the window and stand in the box again when the same
   thing is written next; the window says so.
5. **A new note** begins at the place clicked with the tool, at the middle of what is in sight with *Enter*, or beside the last marked line at the nearer edge of the page, so that its icon covers no word.
6. **Only a note's own words can be changed**, since those of a highlight are the words of another thing. Everything can be answered.
7. **A rich note is read plain in the box.** A popup the document itself opens keeps its look until somebody presses it.

## What it costs

The box is not the document's popup: its size, place and colour are not used while it is up. Those belong to the file, and are drawn as before where the file opens the popup itself.

The confined windows keep their own editor of a note: their worker answers a step later, and the box asks it for more than its protocol has. *Note*, *Reply* and *Done* say so there. The Windows window has
the entries dimmed with their reason, until it is given the calls the round's report lists.

## Not chosen

- **The popup itself with buttons.** Its rectangle is the file's.
- **Every letter an edit**, as in a field. A box one can leave has to have something to leave.
- **A question before words are thrown away.** Nothing is thrown away.
