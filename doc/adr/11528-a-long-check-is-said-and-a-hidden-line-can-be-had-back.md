# 11528 — A long check is said, and a hidden line can be had back

Status: accepted, 2026-12-31. Builds ADR 10900, points 1 and 2 (the row *being checked*). Clauses: ISO 32000-2 §12.8.1.
Code: `Messages::told`, `Messages::look`, `Messages::bring_back`, `menu::Does::HiddenNotices`.

## Context

A signed file of some hundred megabytes is read for seconds before anybody can say how its signature stands. Meanwhile the row above the page was empty, and a person could take the document for one that nobody
signed. And a line that was hidden was gone for as long as the document was open, but for its entry in *Notices*.

## Decision

1. ***Signed. Checking the signature…* stands once the check takes longer than a second**, and until its result takes its place. A second is what a person waits without wondering for what; it is a choice. A check
   that is quicker makes no line, for a line that comes and goes at once is only a blink. The clock is the one that takes a finished line away, so no window has a second one.
2. **It is a hint in shape and colour.** ADR 10900 drew grey dots for it. A fifth kind of line would be a new number in the C interface and a new picture in every window, for a line that most people never see.
3. ***View > Show Hidden Notices*** brings back what was hidden in the document in front, with what became known since. It is about every line and not only the signature's: a person who hid a line looks for the line, and
   does not know which kind it was. Where nothing is hidden, it says so.
4. **Only what still holds comes back**: a line about how the document is, which is said once. A save that failed, a question, a thing done were of their moment, and are in *Notices*.
5. **That an issuer is being asked is a hint too, and stands before the warning it was asked from.** It had the tick of a thing done, over a question nobody had answered yet. It keeps the place of a thing done,
   because the answer takes that place, and because the person pressed the button and looks for what it did.

## Left open

The confined windows have no line above the page, and dim the command.
