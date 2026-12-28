# 10903 — The signatures panel lists people and what they signed, in order

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3460. Clauses: ISO 32000-2 §12.8.1, Table 255.

## Context

**Elsewhere.** A panel at the side with a tree: *Rev. 1: Signed by …*, under it lines on change, identity and time [A-forum, O-code, F-panel]. The
details are two dialogues further on, *Signature Properties* and *Show Certificate*.

**How it goes wrong.** Four windows to learn why somebody is not known. A tree that is closed when it opens. Papers' bar, *Document has been
digitally signed*, leads into the document's properties [P-view, P-code].

**Better in a specialised tool.** Foxit's panel lists the changes made after each signature, and a click goes there [F-version].

**Ours.** None. *Signed revision* (Shift+O) goes through them one at a time (`crates/viewer-host/src/menu.rs:209`).

## Decision

1. ***Signatures* in the side bar, beside the outline**, opened by the line's *Details* or a click on a signature on the page.
2. **A list in the order of signing, as a story**, one card each, and between the cards what was changed:

   > ✔ **Signer One**, Example Ltd · 3 May 2027, 14:02 · *time stamped*
   > *Approved. Confirmed by: Example Root, which your company trusts.*
   > — then: *2 fields filled in, page 1* —
   > ? **Signer Stranger** · 4 May 2027, 09:10 · *by the signer's own clock*
   > *Nobody you trust vouches for this certificate.* **How to find out**
   > — then: *text changed, page 1* · **Show** —
   > **Now**: *the document as you see it*

3. **A card opens in place** to five lines: *Changed?*, *Who?*, *When?*, *Still in force?*, *Method*, each with its own mark, and at the end
   *Certificate*, *Show what was signed*, *Copy the full report* (10916).
4. **A click on a card goes to the signature's place**; an invisible one says *not shown on any page*.
5. **The card under the pointer frames its signature on the page**, and the other way round. A plate in the strip beside the page (ADR 11102) opens the same
   card; the panel is the whole story, the strip what matters on this page.
6. **Today's sentences are the full report**, unchanged, behind the last button.

**Systems.** A list of the toolkit; keys and screen reader as in the outline's list.

**Beneath.** The report as data, a card for each `Verdict` and each `Compared`; no new checking. **Size:** 3 rounds over four windows.

**Scope.** In scope. **Left to the owner.** Side bar or right side; round 3458 has the panels' places.

## Not chosen

*Dialogues*: they hide the page one is asking about. *A tree*: there are two levels. *Newest first*: a story is read from its beginning.
