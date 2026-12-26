# 10262 — What waits behind a read carries the document, the page and the field it was meant for

Status: accepted. Session 3338. Review 3337's C01, C02, C03 and C08. Builds on ADRs 9993, 10181 and 10192, and
answers the third line of ADR 10192's *What it costs*. Amended by ADR 10349.

Code: `crates/viewer-host/src/in_order.rs` (`Given`, `Behind`, `next_due`), `loading.rs`
(`documents_with_an_edit`, `field_changed_by`), `native_window.rs` (`next_command`, `waits_for_its_document`,
`turn_the_box`), `crates/viewer-core/src/viewer.rs` (`InFront`), `crates/viewer-ui/src/bin/quorra/dispatch.rs`.

## Context

What a person does while a page is read may wait for it. It is meant for what is on the screen: a page, a control,
a tab. What waits before it can take each of those away. ADR 10192 looked again after a wait for a key and for a
click whose window caught up first, and not for the commands that waited themselves. So a check box turned after the
page had been asked to go was turned on a page nobody saw. A tab chosen during a read is in front in the window at
once and in the viewer after the read. Between the two, a press, a key or a toolkit's control acted in the other
document, where a copy of the same form has a field of the same name at the same place. And a close asked about the
tab in front for an edit that belonged to the tab before it.

## Decision

**Each command that waits is kept with what it was given for** (`Behind`): the document, and where the command names
something on the page, that too. A box turned names its control, and an annotation placed, moved or sized names what
stood at the point. A value typed, a choice, a file chosen for a field, and every edit that names an annotation by
its object need the document alone: they mean the same whichever page is up, and what somebody typed is not to be
lost to a turn. A document is known by its name and by the file it holds, so another file
opened under the same name is another document. A command about the window's tab, as Undo and Save are, is given for the
tab that the person had chosen; every other one for the document the viewer was showing.

**It is asked whether that still stands when its turn comes**, and not when the read lands: the command before it is
carried out first, with everything that brings on. Where it is gone nothing is done, and the window says so once for
a run of such commands. This holds for every kind of edit and every kind of field. The release of a button is always
carried out, since a press without its release leaves the pointer held.

**While the viewer has yet to follow the window to another tab, a control on the screen belongs to the document that
was left.** The toolkit windows and the C interface's place no control over the page until the viewer is there, and
what is done to one that is still up is said to have gone. `quorra`, which has no controls of its own, does the same with a press
and with typing.

**A close asks which documents hold work that waits**, by walking what waits in order and following each change of
the front (`documents_with_an_edit`).

**A click on a toolkit's box moves the box at once and is sent as the value it moved to.** GTK's and Qt's windows
wrote the viewer's older value back into a box whose click waited, so the tick went out and a second click turned
the box on again.

## What it costs

- A person who acts on the page they were leaving loses the act and is told. The alternative does it unseen.
- A command that waits holds a reference to the file it was given for until its turn.
- Two commands for one gone page are said once, not named one by one.

## What was not chosen

**Dropping what waits when the page or the tab changes.** What was meant for the document that stays, a save among
it, would be lost with the rest.

**Naming the document in each command.** An edit names a field and not a file for every caller of `viewer-core`, and
all but these windows act on what is in front.

## What shows it

`crates/viewer-host/tests/what_waits_was_given_for.rs` has the table: every kind of edit and every kind of field,
each beside what it needs, with the page left, with another document in front, and with nothing gone. An edit kind added to `Edit` does not
compile there until it has its row. The windows are in `crates/viewer-ffi/src/window/in_order_tests.rs` and `closing_tests.rs`,
`quorra`'s `typed_during_a_read.rs`, and the `turned_controls` tests of GTK and Qt.
