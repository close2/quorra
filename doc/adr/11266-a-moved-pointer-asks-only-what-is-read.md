# 11266 — A moved pointer asks only what somebody then reads

Status: accepted, 2026-12-29. Code: `crates/viewer-core/src/viewer/pointer.rs`.

## The question

Every message of the pointer asked where in the page's text it lies, which passes over every glyph of the page, and which link is under it. Only a press and a drag read the first, only a press and a release
the second. And a drag asked for the window to be drawn again at every message, although most of them stay within the character the last one was on.

## Decision

1. **The place in the text is asked for a press and a drag alone**, and still before §12.5.5's appearance changes (ADR 0424).
2. **The link is asked for a press and a release alone.** Which annotation the pointer is on is still asked of every message: §12.5.5's rollover and §12.6.3's events are about a move.
3. **A drag that leaves the selection as it was raises no damage.**

A move over a page of ISO 32000-2 costs 82 thousand instructions instead of 683 thousand. Of 200 messages of one drag 37 draw the window again, where all 200 did.
A drag still passes over the page's glyphs at each message; an index of them is not built, as no measurement asks for it.
