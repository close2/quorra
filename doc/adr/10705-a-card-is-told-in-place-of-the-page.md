# 10705 — A card that waits for an answer is told in place of the page

Status: accepted. Session 3443. Finding 3442-C11. Builds on ADRs 1145, 8568 and 10055.

Code: `crates/viewer-accessibility/src/asked.rs`, `bridge.rs` (`Bridge::ask`), `crates/viewer-ui/src/chrome/spoken.rs`,
`crates/viewer-ui/src/bin/quorra/access.rs` (`attend_to_the_card`).

## Context

`quorra` draws its password prompt, its questions and its print panel itself. None was in the tree it publishes, and none was a reason to
publish. A person who hears the window heard the page, while Enter sent a form and Escape gave up a file.

## Decision

- **While such a card is up the tree holds the card and no page.** It is a modal dialogue with a title, its words in order, and the line that
  names each key and its answer. No key and no press reaches the page then, so a page in the tree would offer what answers nothing.
- **The focus is where the keys go**: the entry, the chosen printer, or the card. An assistive technology announces what the focus comes to,
  so each question has nodes of its own, and a second question moves the focus although it looks like the first.
- **The answers are words and not buttons**, since the card has none. A button in the tree would be one more way to say yes, without the guard
  that a key has (ADR 10370).
- **The whole question is told**, also what the card scrolls or leaves out for want of room.
- **A password is told as its bullets.** Its characters are nowhere in the tree.
- **Nothing is built where nobody listens** (ADR 8568).

## What it costs

- The archive card, the reader's levels and the notices are still not told. They ask nothing on a document's behalf, and Escape ends each.
- `quorra-confined` publishes no tree, of a page or a card. That is a matter of its own.
- No assistive technology has been listened to: the tests read the tree that is published.
