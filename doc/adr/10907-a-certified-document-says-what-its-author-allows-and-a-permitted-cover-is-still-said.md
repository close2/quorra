# 10907 — A certified document says what its author allows, and a permitted cover is still said

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3460. Clauses: ISO 32000-2 §12.8.2.2, Table 257, §12.8.2.4,
§12.7.5.5 Table 236.

## Context

**Elsewhere.** Acrobat calls it a *Valid Certified Document* in the panel [A-validate]; Foxit shows a message on opening [F-valid]. LibreOffice
calls every permitted filling in *partially signed* (seen).

**How it goes wrong.** Two published attacks use what the author allowed: a comment, or a further signature's box, laid over the text [K-cert]. 15
of 26 programs fell for the first, 8 for the second [K-press].

**Better in a specialised tool.** The EU service checks whether annotations lie over content [D-doc].

**Ours.** Forbidden changes are found and refused, with the clause (`crates/viewer-core/src/notes.rs:2853-2938`); better than Poppler, which calls
the same file valid (seen). A comment over the sum is *permitted*, and nothing more is said (file 08).

## Decision

1. **The card and the line say the author's rule**, not a number: *No changes allowed.* · *Only filling in and signing are allowed.* · *Only
   filling in, signing and comments are allowed.*
2. **Kept, the line stays green**: *Certified by Signer One. Only what they allow was changed.*
3. **Broken, it is red**: *Something was changed that Signer One did not allow: text on page 1.* and *Show it*. §12.8.2.2 has it invalidate the
   signature.
4. **A permitted thing that covers is said, in amber**: *A comment added after certifying covers part of page 1.* The flag shows what lies under it, and
   *Show what was signed* hides what was added (ADR 11102). Measured by the rectangle and the drawn pixels against the signed version, so that an unknown subtype is caught too.
5. **Locked fields**: *Signer Two locked 4 fields*; a change to one is red with the field's name, by the lock's own rule.
6. **The rule binds a person's own work here through the levels** a reader sets (`off`, `on`, *ask*, *warn*): *Signer One does not allow this. If
   you go on, their certification breaks.*

**Systems.** None. **Beneath.** Table 257 as read today; ADR 11103's comparison. **Size:** 1 round after 11103.

**Scope.** In scope. **Left to the owner.** Is a covering comment amber or red? Proposed: amber, because the clause permits it.

## Not chosen

*Refusing to show such comments.* *A mark of its own for certified files*: a fifth sign, and it would mean *good* as well.
