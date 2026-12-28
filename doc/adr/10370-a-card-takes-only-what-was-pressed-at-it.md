# 10370 — A card takes only what was pressed at it

Status: accepted. Session 3360. Review 3367's C01 (high). Builds on ADRs 9741, 10147 and 10318.

Code: `crates/viewer-host/src/card_keys.rs`; quorra's `window.rs` (`pressed_at`, `card_up`) and `surface.rs`;
quorra-confined's `input.rs` (`press_at`), `exchange.rs` (`Held::Key`) and `frames.rs`; the GTK windows'
`host/pressed_at.rs`; the Qt window's `PressedAt` in `cpp/window.cpp`.

## Context

A question goes up when the document's answer comes in, and the person is typing meanwhile. The confined quorra window
holds the keys pressed while its worker is busy and gave each its meaning when it let it go. A person clicked into a
field, typed a name and pressed Enter; the field's own action asked to send the form; the held Enter then answered
"go ahead" to a question nobody had seen. How long the worker takes is the document's to choose.

The other windows hold no keys, and have the same fault in a smaller size. The display queues keys behind the event
that puts the question up, and a key held down repeats into it.

## Decision

**A question is answered only by a key or a press made after a frame that shows it was on the screen.** Each card has a
number as it is put up, and each frame carries the card in it. A key is marked with the card the screen showed when it
was pressed. When it is carried out it goes to that card if it still stands; if no card was on the screen, it goes to
the field or the page it was pressed for, whatever is up by then; if its card is gone, it does nothing.

**A repeat is the press it repeats.** A key held down since before the question is no answer to it.

**A question that changes under the same card is another card.** The print panel asks for a printer, then for a yes; an
Enter for the first is none for the second.

**The toolkit windows' dialogues have the same rule.** The toolkit gives a key to the window with the keyboard, which is
the dialogue before it has painted. Each question put up by a document, and the print dialogue, drops the keys
that come before its first paint and the repeats of a key that went down in the window under it.

**The C interface asks nothing of a key.** A question is a record its caller takes and answers by a number, so which key
answers is the caller's. Its window never reads a key as an answer.

## What it costs

- A person who answers faster than the first frame of the card has to press again.
- In a toolkit's dialogue the early key is dropped and not given back to the page, because the toolkit has already
  chosen its window. The confined quorra window keeps it for the field, by ADR 10318.
- The second press of a double click has a rule of its own, for the windows whose dialogues are windows (ADR 10658).
- A frame drawn on another thread carries the card it was asked with, so that a card is not taken as seen by a frame
  that was begun before it.

## What was not chosen

**A delay after the card goes up**, as browsers have for a download's dialogue. It guesses how long a person takes. The
frame on the screen is what they can have read.

**Holding the keys back until the card has been answered.** The letters a person typed for a field would arrive in it
minutes later, or in what the answer led to.

**A guard on the dialogues a person opens themselves** (a free text, the preferences). Nothing is asked there that a
document chose.

## What shows it

`card_keys.rs`' own tests; quorra-confined's `keyboard_tests.rs`; quorra's `typed_during_a_read.rs`; `pressed_at.rs`'
own test over a real dialogue; the Qt window's checks.
