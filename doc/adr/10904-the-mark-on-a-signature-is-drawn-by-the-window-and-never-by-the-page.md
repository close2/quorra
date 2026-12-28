# 10904 — The mark on a signature is drawn by the window, and never by the page

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3460. Clauses: ISO 32000-2 §12.7.5.5, §12.5.5, §12.8.1.

## Context

**Elsewhere.** Old Acrobat drew a tick or a question mark into the signature's box; people still look for the green tick [A-forum2 and others of
its kind]. PDF-XChange shows *NOT VERIFIED* there [X-forum]. Others leave the box alone.

**How it goes wrong.** A box on a page is a picture its producer drew. Anybody can draw a green tick. A signer's picture of a signature looks as
trustworthy as the best certificate.

**The standard** decides it. §12.7.5.5:

> A PDF processor shall not incorporate the validation status of a signature (e.g. a checkmark for passed or an X for failed) into the appearance of the signature field.

**Better in a specialised tool.** None found.

**Ours.** The box is drawn as its appearance says, nothing is added. A click does nothing (`crates/viewer-host/src/form.rs:119`).

## Decision

1. **The page stays as its producer wrote it.** Nothing is drawn into the box, on paper or in an exported picture.
2. **The mark stands beside the page**, on a plate in the window's strip, and a line over the page's edge ties it to a frame round the box: ADRs 11102 and
   11106. A mark at the box itself was tried against a page that draws the same, and could not be told from it.
3. **It answers to the pointer**: a click opens the card and darkens the rest of the page. A drawn imitation does not.
4. **A box without a signature behind it has another plate**: a pen, *Sign here* where one may sign (10921), a dashed ring *No signature here*
   where not (11107).
5. **Appearances of our own making** (10919) never contain a tick, a seal or the word *valid*.
6. A signature box that covers text put there before it is marked and said: *This signature covers part of the page* (10907).

**Systems.** None. **Beneath.** The annotation's rectangle and the overlay the windows already draw for a selection. **Size:** none of its own; it is in 11102 and
11106.

**Scope.** In scope: nothing is written. **Left to the owner.** Nothing beyond ADR 11102.

**In charge.** This ADR for the box staying as drawn and for appearances of our own making; ADR 11102 for the layer, 11106 and 11107 for plates.

## Not chosen

*Ticks inside the box* (old Acrobat): it changes a signed picture and can be imitated. *No mark* (Okular, LibreOffice): with five boxes on a page
one cannot tell which is meant.
