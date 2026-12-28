# 10904 — The mark on a signature is drawn by the window, and never by the page

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3460. Clauses: ISO 32000-2 §12.7.5.5, §12.5.5, §12.8.1.

## Context

**Elsewhere.** Old Acrobat drew a tick or a question mark into the signature's box; people still look for the green tick [A-forum2 and others of
its kind]. PDF-XChange shows *NOT VERIFIED* there [X-forum]. Others leave the box alone.

**How it goes wrong.** A box on a page is a picture its producer drew. Anybody can draw a green tick. A signer's picture of a signature looks as
trustworthy as the best certificate.

**Better in a specialised tool.** None found.

**Ours.** The box is drawn as its appearance says, nothing is added. A click does nothing (`crates/viewer-host/src/form.rs:119`).

## Decision

1. **The page stays as its producer wrote it.** Nothing is drawn into the box, on paper or in an exported picture.
2. **At the box's upper right corner stands a small round mark, half outside it**, in the window's layer, of one size at every zoom, with the four
   shapes of
   10900. It is not printed, not copied, and goes with *View*, *Signature marks*.
3. **It answers to the pointer**: a rest says the card's first line; a click opens the card. A drawn imitation does neither, and the line over the
   page would contradict it.
4. **A box without a signature behind it has another mark**: a pen, *Sign here* where one may sign (10921), a grey ring *Nothing is signed here*
   where not.
5. **Appearances of our own making** (10919) never contain a tick, a seal or the word *valid*.
6. A signature box that covers text put there before it is marked and said: *This signature covers part of the page* (10907).

**Systems.** None. **Beneath.** The annotation's rectangle and the overlay the windows already draw for a selection. **Size:** 1 round.

**Scope.** In scope: nothing is written. **Left to the owner.** Whether the marks are on as delivered. Proposed: yes.

## Not chosen

*Ticks inside the box* (old Acrobat): it changes a signed picture and can be imitated. *No mark* (Okular, LibreOffice): with five boxes on a page
one cannot tell which is meant.
