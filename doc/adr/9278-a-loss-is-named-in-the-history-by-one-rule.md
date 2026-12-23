# 9278 — The losses and restatements a reader would see are named in the history by one rule

Status: accepted; ADR 9818 lets five rewrites stand without their entry. Session 3135. Answers review 2390's Q07. Extends ADR 2498 and `doc/adr/2693`
section 2 (a loss's removal is written into `xmpMM:History`, as a condition of the rewrite).
Clauses: ISO 19005-2 section 6.6.6, ISO 19005-4 section 6.7.5.

## Context

The converter named some losses in the output's own `xmpMM:History` — smoothing, a halftone's
name, overprint mode, transfer functions, the CMYK defaults, runs written as drawn, Type 3 widths,
substituted fonts, photographed pages — and wrote nothing for others of the same kind: the JPEG
2000 colour boxes removed, a halftone replaced or its origin removed, `/DefaultRGB`, an image's
`/Alternates` and `/OPI`, a form's `/OPI`, the blend-mode and rendering-intent restatements, the
annotation flags, a page boundary, extra appearance states, `NeedAppearances`, the language tags
and a signature's value. Which were recorded followed the order they were built in. A reader of
the archive could not tell from the file what had been altered.

`glyphs-from-to-unicode`, listed by the audit, was already recorded: it is one of a substituted
font's losses, which the substitution's own entry names (`losing …`), on the same condition.

## Decision

1. `prepare/named_rewrites.rs` holds `NAMED_HERE`, the rewrites above, and one construction for
   their entries: for each failed requirement the decision table answers with the rewrite, the
   clause it cites, the rewrite's word, the loss the table names where it names one, the number of
   places the validator found and the objects at those places (each once, at most twenty, then
   "and more"). The text before them is `Rewrite::describe`, so the entry says what was done.
2. The entry is written where the preparation wants the rewrite; `/DefaultRGB`'s only where its
   construction was built, because the table answers those rows with the intent otherwise.
3. The entry is a condition of the rewrite. Where the packet will not take it (no instant, or a
   packet this tree cannot edit), `decide` refuses whatever decision the row reached that takes
   such a rewrite, because several rows route on a preparation of their own rather than on
   `Prepared::obstacle`; `obstacle` carries the same check for its own callers, and `/DefaultRGB`'s
   construction is withdrawn the way `/DefaultCMYK`'s is.
4. A wanted rewrite of `NAMED_HERE` makes the packet wanted, as every recorded removal does
   (`rewrites_wanted`), so a source already claiming its target still carries the entry.
5. A rewrite whose entry needs something only its own preparation knows keeps its own entry beside
   its module; only a rewrite whose places are the whole of what a reader needs goes here.

## Consequences and what is left

A rewrite that alters a reader's view and is answered by a table row now has a rule rather than a
history of being added one at a time. Tests whose expectation searched the whole output for a key
the rewrite removes (`/OPI`, `HTO`) now search outside the packet, because the entry names the key.

The signature removal asked by `signature_decision` for a signed source that will be rewritten,
where no signature row failed, writes no entry: that decision is not a table row and its sites are
prepared after the packet. That is left open on the queue.
