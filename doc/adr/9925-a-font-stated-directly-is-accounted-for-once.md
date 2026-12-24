# 9925 — A font stated directly is accounted for once

Status: accepted. Session 3259. Review 3260 finding C04. Clauses: ISO 32000-2 §7.3.10, §7.8.3, §9.6.2.

## Context

What a font leaves undrawn is told once for each font, and the account is kept under the font's object number. §7.8.3
gives a resource dictionary its fonts by name and lets each be stated there directly, and such a font has no number.
It was looked up again at every string shown: each show made the font's description afresh, `/Widths` included, to ask
whether it was the one already accounted for. A file of N widths and M strings cost N times M.

## Decision

**The font says where it came from when it is selected, and no show asks again.** `FontOrigin` has three states: no
font selected, a font with an object number, and a font stated directly, which carries a SHA-256 digest of what it
states. The digest is taken once, at the `Tf`, and the shows compare 32 bytes. Two direct dictionaries that state the
same are one font to the account, which is what the number was standing for.

`sha2` becomes a dependency of `pdf-model` proper. It is in the tree already for §7.6's algorithms.

## Consequences

The work is a count a test can hold: 500 strings under one `Tf` read the font once, where they read it 499 times more.
A `Tf` repeated before every string still reads the font each time; that cost is the stream's own length.
