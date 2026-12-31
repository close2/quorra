# 11490 — A signed document does not take the whole screen by itself

Status: accepted, 2026-12-31. Builds point 5 of ADR 11106 for a document that is signed. Clauses: ISO 32000-2 §7.7.2 (Table 29), §12.8.1.
Code: `viewer_host::policy::entering_full_screen`, `Viewer::holds_a_signature`.

## Context

Full screen takes the line and the strip away, the two things that say whether a signature can be relied on and that a page cannot draw. A document asks for it with Table 29's
`/PageMode /FullScreen`, and a person can set this reader to let every document have it.

## Decision

1. **At the levels `warn` and `enter` a signed document stays in the window**, and the window says why. *Present* puts it on the whole screen as any other.
2. **At `ask`, which is the default, the question is put as for any document.** Then the wish is no longer the document's alone: a person decides, with the page in front of them.
3. **Signed means that the file holds a signature**, not that one was found good: nothing has been checked when a document opens. The signature fields are read, and only for a document
   that asks for the screen at one of the two levels, so no other launch pays for it.

## Left open

**A document that only looks signed is not held back.** What looks like a signature is known by the words of a page that was drawn (ADR 11107), and the screen is given before. To read the
first page's words beforehand would put a page's whole reading in front of its first picture; to take the screen away again after it would move the window under a person's hands.
