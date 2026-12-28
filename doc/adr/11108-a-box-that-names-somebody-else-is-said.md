# 11108 — A box that names somebody else than the certificate is said

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3464. Clauses: ISO 32000-2 §12.7.5.5, Table 255.

Completes ADR 10908.

## Context

**Elsewhere.** Two programs got a published fault for showing the name that was typed instead of the certificate's [H-edge, H-nitro]. No program was found that
compares the box with the certificate.

**How it goes wrong.** A person with any certificate at all signs, and the box says *Dr. Clara Holm, Director*. 61.6 % were deceived at first [H-human].

**Better in a specialised tool.** None found.

**Ours.** *Signed by an unnamed signer*; the box is not looked at.

## Decision

1. **The words in the box are compared with the certificate's name.** Where the box has words, holds a phrase of signing followed by a name, and that name shares none of its
   parts with the certificate's person or organisation, the line says: *Signed by Jonas Vale. The box on page 1 does not carry this name.* Amber.
2. **The card quotes the box** as the document's words: *In the box: "Digitally signed by Dr. Clara Holm"*, and *The words in the box were chosen by whoever signed.*
3. **No remark** where the box has no words, only a picture, or another script than the certificate; and none for a second first name, a title, a changed order or an
   accent. A certificate for a company with a person's name in the box gets the company's name in the line and no remark, if the certificate's organisation is in the box.
4. **It says nothing against the signature**: its plate says *the box says another thing*, and the check stands beside it.
5. **It is not a reason to change the box** (ADR 11106, point 4).

§12.7.5.5 leaves this comparison to a person: it keeps the appearance out of verification, as something for a human verifier to look at. The remark is therefore
not part of the verdict and never changes it.

**Systems.** None. **Beneath.** The words of the appearance, with the extraction we have. **Size:** 1 round, after ADR 10908.

**Scope.** In scope. **Left to the owner.** Whether amber is too much for something a careless office does honestly. Proposed: amber.

## Not chosen

*Hiding the box*: the producer's page. *Covering it with the certificate's name*, as the authors of [H-human] tried: one no longer sees what was drawn.
