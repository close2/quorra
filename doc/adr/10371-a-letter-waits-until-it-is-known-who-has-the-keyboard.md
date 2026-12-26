# 10371 — A letter waits until it is known who has the keyboard

Status: accepted. Session 3360. Review 3367's C02, C03 and C07. Builds on ADR 10318.

Code: quorra-confined's `permissions.rs`, `input.rs`, `typing.rs`, `worker.rs` and `exchange.rs`.

## Context

The confined quorra window learns from its worker which field a click or a Tab gave the keyboard to. Until the answer is
in, a letter waits. Three ways past that were left.

- `r`, which opens the restrictions card, was taken at once. "Harry" typed behind a click became "Hay".
- A letter whose field had gone sets `astray`, so that what follows is not read as commands. A click ended it as
  the button went down. A letter from before the click, carried out later, set it again, and every letter meant for
  the clicked field was refused.
- A worker that ended while the click was out took the answer with it. The letters behind it were then the page's,
  and `q` closed the window over the edits that had just been brought back.

## Decision

**A key goes to what was under the person's hands when they pressed it**, and until that is known it waits. No
letter is excepted: `r` waits as `q` does.

**`astray` ends where the click is carried out and its question answered**, in the order of the queue.

**A worker that ends while a click or a Tab is unanswered leaves the keyboard astray.** The letters behind it are said
and do nothing, until the person clicks, presses Tab or presses Escape.

## What it costs

`r` for the restrictions card, pressed while the worker is busy with a click, opens the card when the answer is in.

## What was not chosen

**Making the click again in the next worker.** Its action may be what ended the first (ADR 9995).

## What shows it

`crates/viewer-ui/src/bin/quorra-confined/keyboard_tests.rs`, one test for each sequence.
