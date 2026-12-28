# 10909 — Trusting a certificate is a short question that says what follows

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3460. Clauses: RFC 5280 section 6.1; ISO 32000-2 §12.8.1.

## Context

**Elsewhere.** Acrobat: properties, certificate, *Trust*, *Add to Trusted Certificates*, boxes [A-trust]. Foxit the same [F-trust]. Nitro:
*Trusted Contacts* [N-contacts].

**How it goes wrong.** People do it to be rid of a warning [A-forum]. In Acrobat's box the right to run privileged scripts and to reach the
network stands under the same heading. In Foxit a trusted root is never asked about withdrawal again, which the window does say. Trusting a
self-made certificate out of the file itself proves nothing: the forger made it.

**Better in a specialised tool.** Power PDF's *Verify Identity* sends one to the signer to compare the certificate's number [T-verify].

**Ours.** Only `--trust-anchors`, a directory (`crates/viewer-host/src/policy.rs:3052`). ADR 1039: none built in.

## Decision

1. ***How to find out*** on a card that cannot be confirmed opens a sheet with one sentence and two ways: *This document does not prove who made
   the certificate. Ask Anna Berg, by a way you already know (not by this document or its e-mail), to read you these six words.* Under it the
   certificate's fingerprint as six words and as digits.
2. Then a choice, none of them ticked beforehand:
   - *Trust this certificate only* · *Signatures made with it will be confirmed.*
   - *Trust everyone Example Root vouches for* · *Every certificate it ever issues will be confirmed. Choose this for your company, not for a
     person.*
   - *Do not trust*
3. **Trust is for judging signatures and for nothing else.** It gives a document no right: scripts, network and files stay with the restriction
   levels.
4. **A trusted certificate is still asked about withdrawal** (10912).
5. **It is undone where it is seen**: the card says *Trusted by you on 4 May 2027* with *Take back*; the list is in 10910.
6. No *do not ask again*, and no *trust* button in the line over the page.

**Systems.** None. **Beneath.** A single certificate as an anchor for itself, beside roots; a file of the person's anchors. **Size:** 2 rounds.

**Scope.** In scope. **Left to the owner.** The words for a fingerprint: which list, in which languages.

## Not chosen

*Trust on first sight*, as for a remote machine: a contract is often seen once. *Taking a certificate from the document in one click.*
