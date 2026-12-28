# 10914 — A signature says until when it can be checked, and a time stamp is no signer

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3460. Clauses: ISO 32000-2 §12.8.4, §12.8.5; ETSI EN 319
142-1; RFC 3161 section 2.3.

## Context

**Elsewhere.** Acrobat's four sentences on time are the clearest found: the signer's clock, stamped, stamped but not to be verified, expired
[A-validate]. *LTV enabled* in a panel; Foxit has *Long-term validation* [F-ltv]. Firefox and LibreOffice call a file with a document time stamp
unverifiable or invalid (seen, file 14).

**How it goes wrong.** *LTV* means nothing to anybody. Nobody says *until when*.

**Better in a specialised tool.** The EU service names the level (B, T, LT, LTA) and gives the dates between which one should renew [D-doc].

**Ours.** Stamps are checked and the material counted (`crates/viewer-core/src/notes.rs:1641-1719`). But the document's stamp is *also* reported
as an unnamed signer's refused signature (F3), and one that is not established takes the word from all others (F8). The level is owed by ADR 9337.

## Decision

1. **A document time stamp stands in the panel as a line between cards**: *3 May 2027, 14:03: Example Time Authority confirms that the document
   was like this.* Never as a card, never counted.
2. **On each card, *When?***: *Proven by a time stamp of …* · *By the signer's own clock* · *A time stamp that cannot be confirmed; by the
   signer's clock …*
3. **And *How long?***: *Can be checked until about March 2036.* · *Can be checked only as long as Example CA answers.* The day is the end of the
   outermost stamp's certificate or method, whichever is first.
4. **The level is in the full report**, and in a rest of the pointer: *B-LTA*.
5. ***Keep it checkable*** in the panel's menu, where the answer is *only as long as*: gets what is missing with leave (10912), adds it and a time
   stamp by an update. It is offered and never urged.
6. An unproven document stamp takes nothing from a signature that holds without it; it is said as its own line.

**Systems.** None. **Beneath.** 9337's levels; the update for §12.8.4 exists as *Save the fetched revocation material*; the stamp needs 10922.
**Size:** 2 rounds; F3 is a small part.

**Scope.** In scope: material and a stamp mark nothing on a page. **Left to the owner.** F3 ahead of the plan?

## Not chosen

*The letters LTV.* *A warning as the day comes nearer*: the person who opens a file is seldom its archivist.
