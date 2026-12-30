# 10902 — A check has three results, and a reason in plain words

Status: accepted, its names built by ADR 11337 (`doc/questions/A2948`), in the smaller plan. Session 3460. Clauses: ISO 32000-2 §12.8.1; ETSI EN 319 102-1
clause 5.1.3; RFC 5280 section 6.

## Context

**Elsewhere.** Acrobat: valid, unknown, problems. Nitro: Pass, Conditional Pass, Fail [N-mac]. Foxit: five icons [F-valid]. Firefox: six states,
of which an unsupported kind is red like a broken one (seen).

**How it goes wrong.** *Unknown* covers a stranger, a company's own authority, no network and an unsupported kind: four things with four different
ways on.

**Better in a specialised tool.** EN 319 102-1 has three results and some thirty reasons, and the EU service prints them in capitals [D-doc].
Right, and unreadable.

**Ours.** One reason of a precise list (`Reservation`, `crates/pdf-signature/src/verdict.rs:382-499`), said in the clause's language: *every
certification path to a supplied anchor was refused*.

## Decision

1. **Three results**: *Confirmed*, *Cannot be confirmed*, *Do not rely on this*. They map onto the standard's passed, undecided and failed.
2. **Each reason is one sentence for the person and one way on.** The precise words stay one click under it.

| reason | result | sentence | way on |
|---|---|---|---|
| issuer unknown | cannot | *Nobody you trust vouches for this certificate.* | *How to find out* (10909) |
| self-made | cannot | *The signer made this certificate themselves. It proves that the same key signed, not who holds it.* | the same |
| no answer on withdrawal | cannot | *It was not asked whether the certificate was withdrawn.* | *Ask now* (10912) |
| offline | cannot | *The issuer could not be reached.* | *Try again* |
| expired, time not proven | cannot | *The certificate ran out on 1 May 2026, and nothing proves that the signature is older.* | |
| withdrawn before signing | do not | *The certificate had been withdrawn on 2 March 2027.* | |
| old algorithm | cannot | *Signed with a method that can be forged today (SHA-1).* | |
| kind not supported | cannot | *This program cannot check this kind of signature.* | |
| bytes altered | do not | *What was signed has been altered or damaged.* | |
| certificate not for signing | do not | *The certificate was not issued for signing documents.* | |
| forbidden change | do not | *Something was changed that the person who certified it did not allow.* | *Show it* |

3. **Undecided is never red, and never green.** What we cannot do is not the document's fault.
4. **One reason, the first that decides**, as today; the others stand in the panel.

**Systems.** None. **Beneath.** A sentence for each `Reservation`, held complete by a test over the list. **Size:** 1 round.

**Scope.** In scope. **Left to the owner.** Nothing.

## Not chosen

*The standard's names on the surface.* *A percentage*: trust is not a quantity. *Fewer reasons*: each has another way on.
