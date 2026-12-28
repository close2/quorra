# 10922 — The time comes from a server one chose once, and what is needed later is kept with it

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3460. Clauses: RFC 3161; ISO 32000-2 §12.8.4, §12.8.5; ETSI
EN 319 142-1.

## Context

**Elsewhere.** Acrobat: a list of servers in the settings, one marked as the usual one, user name and password [A-stamp]; a box *Include
signature's revocation status* [A-verify]. Foxit asks *Allow* or *Block* at each signing, and says that the computer's own clock is not
recommended [F-time].

**How it goes wrong.** No server is set as delivered, so nobody has a proven time, and nobody notices for years. With Foxit's *Block* the signing
goes on with the clock.

**Better in a specialised tool.** The EU service signs at a chosen level and adds to a signature later [D-doc, D-demo].

**Ours.** Stamps are read and judged. None is asked for. The material can be saved into a document (*Save the fetched revocation material*,
Ctrl+Shift+R).

## Decision

1. ***Time* in the sheet has two rows**: *This computer's clock* (delivered) and *Proven by a time server*. The second, chosen the first time,
   asks for the server: one from the company's policy, one typed, or one from the EU's lists. No server is built in: each has its conditions.
2. **What goes out is said there**: *The server gets a number made from your signature. Not the document, not your name.*
3. ***Keep it checkable for years*** is one switch: the answers about withdrawal and the time stamp, asked for in one question that names every
   address (as `revocation_fetch.rs` does), stored by the update after the signature. The card then says until when (10914).
4. **The server does not answer**: nothing is signed yet; *Try again* · *Another server* · *Sign with this computer's clock*. The last one is
   never taken by itself.
5. **The stamp is checked before it is written**, with our own judge.
6. ***Add a time stamp*** without signing: §12.8.5's document stamp, for *this existed on that day*. No certificate is needed. It stands in *Sign*
   beside *Sign…* and says that it needs none, since who looks for it has no certificate.
7. A company fixes the server by 10911.

**Systems.** None. **Beneath.** RFC 3161's request over the way a submission takes, with its levels; the check exists
(`crates/pdf-signature/src/timestamp.rs`). **Size:** 2 rounds after 10917; point 6 alone 1.

**Scope.** In scope: nothing is drawn. **Left to the owner.** May we propose servers by name?

## Not chosen

*A server of ours.* *Levels by their letters in the sheet.*
