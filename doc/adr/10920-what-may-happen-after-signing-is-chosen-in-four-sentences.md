# 10920 — What may happen after signing is chosen in four sentences

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3460. Clauses: ISO 32000-2 §12.8.2.2, Table 257, §12.8.2.4,
§12.7.5.5 Table 236.

## Context

**Elsewhere.** Two different commands: *Digitally sign* and *Certify*, the second with a list *Permitted Actions* [F-certify]; and *Lock document
after signing* [A-sign].

**How it goes wrong.** *Certify* or *sign*? The difference is in no dialogue. After *Lock* the next signer is stuck and must ask for the original
[A-limits]. That one can certify only before anybody has signed stands on a help page [A-over].

**Better in a specialised tool.** None found.

**Ours.** All three rules are read and judged (`crates/viewer-core/src/notes.rs:2770-2938`); none is written.

## Decision

1. **One question in the sheet, *After this, others may***:

| words | what is written |
|---|---|
| *sign, fill in and comment* (delivered) | an approval signature, no rule |
| *sign and fill in* | certifies with `/P` 2 |
| *sign, fill in and comment, and I vouch for the document* | certifies with `/P` 3 |
| *nothing more* | first signer: certifies with `/P` 1. Later signer: the field's lock over all fields |

2. **The word *certify*** stands small beside it, for those who look for it, with *Only the first signer can do this*. Where somebody signed
   before, the two certifying rows are away and the reason stands there instead.
3. ***Nothing more* warns** when fields for others are still empty: *2 people are still to sign. After this they cannot.*
4. ***Only these fields*** under *More* locks what one filled in oneself, and leaves the rest: the kindest lock, and nobody offers it plainly.
5. **Comments being allowed is not free**: beside `/P` 3 stands *Comments can cover text* (10907).

**Systems.** None. **Beneath.** The transforms' dictionaries, `/Perms`, `/Lock`, and §12.8.2.2's rule that a certifying signature comes first.
**Size:** 1 round after 10917.

**Scope.** CLAUDE.md: what a user does to a document already open is not authoring. A signature fills a field and is appended by §7.5.6.

**Left to the owner.** Which row is delivered. Proposed: the first, for it breaks nothing.

## Not chosen

*Two commands.* *A password against changes in the same step*: encryption is another thing, and must come before signing.
