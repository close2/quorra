# 10372 — One place owns which document is in front

Status: accepted. Session 3360. Review 3359's C01, C02 and C09. Builds on ADRs 1303, 10262 and 10349.

Code: `crates/viewer-host/src/in_order.rs` (`Order::next`, `Window`, `Turn`), `native_window.rs` (`GivesBack`,
`opened_in_a_tab_behind`), `crates/viewer-core/src/viewer.rs` (`opened_over`, `stands_in`), and the `opened` of each window.

## Context

There are two fronts. The window's is the tab that is selected and moves as it is chosen. The viewer's is the document
it answers about, and it moves when the `Command::Focus` is carried out, which may wait for a page's read. An open moves
both when it is carried out, and one opened behind moves them back.

Nothing decided between them. A file opened behind and a tab chosen after it, both waiting, left one tab selected
and another document's page under it. And a file that opened in the tab that had been left was taken in as the front
tab's: its layout, its levels and its panels replaced those of a document it had nothing to do with.

## Decision

**What a person does is carried out in the order they did it, and the last of it wins.** `Order` hands every window its
next command, and with it says which tab to bring to the front:

- a `Command::Focus` that waited brings its tab with it, unless another one waits behind it;
- when nothing waits and the two fronts are apart, the viewer is brought to the window's, which is what the person sees
  selected.

**A document opened behind gives each front back to what it was taken from**: the window's to its tab, the viewer's to
the document it had. The two may differ, and the tab chosen comes in its turn.

**A file that opens in a tab behind the front renews that tab's own state and touches nothing of the front's.** What
it asks of a window is asked when its tab is chosen, as of a document opened behind.

**A file that takes the tab in front puts down what was put to the one before it**, whether it came under a name of its
own or, as an embedded file does, under the tab's: the field being typed into, the menu, and the archive card.

## What it costs

A tab may be seen to change twice where a person opens a file and chooses a tab during one read. That is the order in
which they asked for it.

## What was not chosen

**Moving the window's front only when the viewer's moves.** The strip would then not answer a click for as long as a
page takes to read.

**Refusing a change of tab while something waits.** It hands the wait to the person.

## What shows it

`crates/viewer-ffi/src/window/in_order_tests.rs` and quorra's `typed_during_a_read.rs`, both orders, in front and behind.
