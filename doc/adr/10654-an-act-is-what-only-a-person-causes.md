# 10654 — An act is what only a person causes

Status: accepted. Sessions 3425 and 3443. Findings 3423-C01 and C05, 3442-C06 and C07. Builds on ADR 10445.

Code: `crates/viewer-host/src/question_queue.rs` (`is_the_persons`, `InARow::acted`); `quorra-confined/input.rs` (`pressed_where`);
`crates/viewer-gtk/src/host/pressed_at.rs` (`repeats`).

## Context

A document may put three questions in a row; an act of the person's begins the count again. A field that loses the keyboard is committed, and
a commit counted as an act. A dialogue takes the keyboard from the field that has it, so each question gave the next its turn, and the limit
held nobody. The other way round, a click on an outline entry was no act: a person who followed four links from the side panel was asked
whether the document may go on.

## Decision

**A command counts where nothing but a person's hand causes it.** The list is closed, in one function:

| counts | does not |
|---|---|
| a press on the page | a move, a release |
| words typed, an annotation made or changed | a file read for a field, because it is read as the field is left |
| Enter in a field | a field left, for whatever reason |
| a row of the side panel: an entry, a page, a layer, an attached file | a tick, a frame, a size, the answer to a question |

A window's own keys count too, a held key's repeats and a key pressed at a card do not. GTK says of no key press that it repeats, so the
window keeps which keys are down in any of its windows: the key that closed a question goes on in the window under it, and is the same act.
A new command counts for nothing until it is put in
the list, which errs towards one question more.

## What it costs

- A field left by Tab counts for nothing by itself. What was typed into it had counted, letter by letter.
- A person who only chooses a file and leaves the field has not acted, so the document's fourth question is asked about.
