# 10192 — What waits is done before a value is made out of it, and typing leaves the loop its turn

Status: accepted. Session 3324. Review 3323's C01, C02, C03, C04 and C07. Builds on ADRs 10139, 10147 and 10181.

Code: `crates/viewer-host/src/in_order.rs`, `loading.rs` (`waits`, `read_on`, `read_again`), `native_window.rs`
(`catch_up`, `ready_for_the_key`, `ready_for_the_click`, `land_the_turn`), `crates/viewer-core/src/viewer/anticipation.rs`
(`put_off_the_read`), `viewer/layout.rs`, `crates/viewer-ui/src/bin/quorra/typing/in_order.rs`, `dispatch.rs`.

## Context

While a page is read on a thread of its own, some commands wait for it, and the viewer goes on answering as it
stood before them. Almost everything a person does to a form is made out of such an answer: a click on a check box
sends the other value than the box has, an arrow on a list the option after the selected one, a letter the field's
text with one character more. Only `quorra`'s typing had what waits done first. So two clicks on a box could send
one value twice; a press on a field a turn was about to take away gave the keyboard to nothing, and the letters
after it were the page's commands, `s` to save among them; and a password's characters were let go when the turn was
asked for and not when it was made.

And since a page that changes while it is read is read again (ADR 10181), somebody typing beside a slow page has a
read out always. A window's loop does its other work only while none is: a search's steps, a script's timers, a
question's deadline, the next document. None of it came round. Nor did a frame of the slow page, where drawing it
takes longer than the next change: each new request replaced the one being drawn.

## Decision

**Before a window makes a command out of what the viewer holds, everything that waits is carried out**, the reads
that hold it taken in where the window stands. The rule for which keys those are is one function,
`in_order::key_waits`: a key that operates the control with the focus, one that moves the focus, and one that would
operate a control where something waits that may change which has it. A click on a control is always one. In `quorra`,
which draws its controls itself, every press on the page is. A key that names its own work waits in its turn.

**What the key or the click was meant for may be gone by then, and then nothing is done and it is said.** For a key
that is another annotation with the focus; for a click, another page or another place under the pointer.

**Letters meant for a field that has gone are kept from the page** in `quorra`, whose page has letters for commands.
After a press on a field that was taken away, or typing that went on while a turn waited, letters are said and do
nothing until a press on the page, Escape, or any key that types nothing. A turn made at once is no such case: the
field left when the key was pressed.

**A field is left when the turn is made**, not when it is asked for, and a password's characters are let go when the
keyboard goes. A turn past the last page moves nothing, and typing goes on.

**A toolkit's control keeps what was typed into it while the change waits.** GTK's and Qt's windows write a field's
value back into its control after everything they do. Where the change to it waits behind a turn and a press, the
viewer's value is the older one: written back, it took each letter out of the control again, and three letters typed
came to the last of them. The window asks which fields those are (`loading::fields_changed_behind`) and writes nothing
into their controls until the change is made, as the window whose viewer is in another process already does (ADR 9749).

**A box turned beside a read is turned at once** where nothing else waits, as a scroll moves at once: the page its
action may lead to is left unread as an uncovered one is.

**The next read is put off for one round of the loop's other work** where every page it would be of has a picture
already. `quorra` does its round and hands the read out; the toolkits' windows and the C interface's, whose only such
work is a search, do so where one runs, and its next step hands the read out. A page nobody has seen is not put off.

**A frame of a page that is behind is drawn to its end** before another is asked for at the same size. It is of a
state the document had, and the page as it stands is asked for the moment it is up.

## What it costs

- The window stands still where a key or a click comes behind something that waits: for the rest of the read that is
  out, and for the reads what waits brings on. It takes two acts within one read, the second of them on a control.
- A round of the loop between two reads of a page somebody is changing: one page's reading for a search, a timer's
  script. The page is a round later as it stands.
- The mouse on a page that is drawn by a toolkit's window, away from its controls, waits in its turn as before and is
  not looked at again when the page under it changes.
- A caller of the C interface that writes `Fields` back into controls of its own is not told which change waits. It
  has to leave the control that has the keyboard alone.

## What was not chosen

**A value kept by the window until the viewer has it.** ADR 10181's reasons hold: a field may take less than it was
sent, which only the viewer knows.

**Commands that say "the other value" or "the next option".** They would need no catching up, and would be decided
under a page the person never saw.

**A letter after a lost field carried out as the page's.** It is what the key means on the page, and not what the
person who is typing means.

## What shows it

`moving_beside_a_read.rs`: `a_box_turned_beside_a_read_waits_for_nothing`,
`a_search_goes_on_while_every_read_meets_a_change` (five steps to five reads), `a_page_with_no_picture_yet_is_not_put_off`
and `a_page_slow_to_draw_goes_up_while_every_read_meets_a_change`. `quorra`'s `typed_during_a_read.rs`, from
`a_letter_for_a_field_that_a_turn_took_away_is_no_command` on. The C interface's window, which has the toolkits' shared
half and no toolkit, in `crates/viewer-ffi/src/window/in_order_tests.rs`. The controls that keep what was typed, in
both windows' `turned_controls` tests.
