# 11104 — Every signature that holds is a baseline, not only the last

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3464. Clauses: ISO 32000-2 §12.8.1, §7.5.6.

Completes ADR 10901's table.

## Context

**Elsewhere.** Foxit offers each version [F-version]. Which one the others compare with is mostly *not found*.

**How it goes wrong.** Anna signs 100 euro. Somebody makes it 900. Jonas signs. Both signatures are good, and since the last one nothing was changed. Of
the ways to compare that were tried, only the one against the **first** signature shows it.

**Better in a specialised tool.** None found.

**Ours.** The same file gets no word about its price.

## Decision

1. **A baseline is every signature whose sum fits and whose arithmetic holds**, whoever made it. A place is marked when it differs from any of them.
2. **A flag names the interval, never a person who did it**: *Changed after Anna Berg signed and before Jonas Vale signed. Jonas Vale's signature covers the present
   text.*
3. **The line says who signed what one sees**: *Jonas Vale signed what you see. Anna Berg signed another version: 1 place on page 1 is different.* It is amber.
4. **Holding S shows the version of the signature last chosen**, by default the earliest that differs; the line says whose it is.
5. **A later person's signature, its box, a time stamp and permitted fillings-in** are what signing one after another is, and light nothing (ADR 10901,
   point 3), unless they cover signed content (ADR 10907, point 4).
6. **A signature whose sum does not fit is no baseline.** Compared all the same, document 40 showed *no difference*, for both versions come from the altered bytes. No
   place is marked for it; an earlier one that holds goes on being used.
7. **An unknown signer is a baseline**, with the question mark kept: what was signed is known, only not by whom.

**Systems.** None. **Beneath.** One comparison for each baseline; equal versions share it. **Size:** 1 round, for words alone, with F1 in stage 0.

**Scope.** In scope. **Left to the owner.** Nothing.

## Not chosen

*The last signature only*: silent in the case above. *The first only*: an honest later correction that both signed would be lit for good; it is lit here too, but the
words say that the later signer signed it.
