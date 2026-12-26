# 3356 — What a signed document admits, read as somebody who hides a change

2026-12-26, `pdf-viewer-audit3356`, `round-3356` at `63e039ed0`. A read-only audit; no code changed.

- **Subject.** Round 3352 (`4fc8e98ef`), with ADRs 10342 to 10345 and the answers A2770 and A2772.
- **Result.** [Review 3356](../reviews/3356-what-a-signed-document-admits-audit.md), `3356-C01` to `C06`: 1 high, 4 medium, 1 low.
- **C01, high.** One flag stands for the trailer's `/Info` and the catalog's `/Metadata`, so an update can write one over the other. The
  metadata stream or the information dictionary is gone, and the change is called a new date.
- **C02.** A trailer added without `/Info` or `/Encrypt` is told as no change.
- **C03.** A store with its declared extension, followed by a second signature, is refused at every level.
- **C04.** A packet with 65 000 namespace declarations on one element costs the square of their number.
- **C05, C06.** A revocation list is dropped from the applicability report without a word where its signature could not be checked, or
  where a certificate under the issuer's name is not the issuer's.
- **Held.** The packet reader in every spelling the brief names, what may stand in `/Extensions`, and the allowance for added pages.
- **Question.** Q2855: is a trailer that leaves an entry out a change to a signed document?
- **Not covered.** What the review lists as not read.
- Two fix groups; they share no source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
