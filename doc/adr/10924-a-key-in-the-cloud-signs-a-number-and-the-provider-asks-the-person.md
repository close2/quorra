# 10924 — A key in the cloud signs a number, and the provider asks the person

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3460. Clauses: Cloud Signature Consortium API 2.1; ISO
32000-2 §12.8.3.4.

## Context

**Elsewhere.** Acrobat and Acrobat Sign: choose a provider from a list, log in in a window, confirm with a second means [A-cloud]. Adobe's list of
members has a column for those that take part [A-aatl].

**How it goes wrong.** A log-in that opens within a program shows nobody whose page it is; where Acrobat's opens was not found. The interface also
lets a provider ask for the whole document [C-api].

**Better in a specialised tool.** The interface itself: a digest goes out, the person confirms at the provider for exactly this digest, a
signature comes back [C-api]. With the confirmation bound to the digest, a program cannot sign something else with it.

**Ours.** Nothing.

## Decision

1. ***Cloud* is one more source in 10918's list**: *Anna Berg · at Example Trust · until 2029*. Added by *Add a provider …*: the address, from the
   provider or the company's policy. **No list of providers of ours.**
2. **The log-in opens in the person's own browser**, where the address and the saved passwords are, and comes back by itself.
3. **Before it goes out**: *Example Trust gets a number made from this document and learns that you sign now. It does not get the document.*
4. **Only providers that sign a digest** (`signatures/signHash`) with a confirmation bound to it. Those that want the document are refused with
   that sentence, not worked round.
5. **While it waits**: *Confirm on your phone …*, with the number's first six signs, which some providers show too. *Cancel* always works.
6. **For several documents** all digests go in one confirmation, and the provider says how many.
7. What comes back is checked by our own judge before it is written.
8. **The log-in is kept only until the program ends**, unless the person says otherwise; then in the system's store for secrets.

**Systems.** The browser's way back: a scheme on Windows and the Mac, a local address on Linux. **Beneath.** 10918's trait; the TLS the host has
for submissions. **Size:** 3 rounds, and a provider to try it with.

**Scope.** As 10917. **Left to the owner.** Is there a provider? Without one it cannot be built honestly.

## Not chosen

*Being a provider.* *The log-in in a window of ours.*
