# 3434 — A map's readable part, read as a change

2026-12-27, `pdf-viewer-audit3434`, `round-3434` at `40aea24ea`. A read-only audit; no code changed.

- **Subject.** Round 3409 (`40aea24ea`), which mends review 3408, and `r3409/for-3392.patch` on top of it.
- **Result.** [Review 3434](../reviews/3434-a-maps-readable-part-audit.md), `3434-C01` to `C06`: 0 high, 1 medium, 5 low.
- **C01.** A judgement of the source laid over a file written whole has its places renumbered and not `named`, the list the repairs read. So 3408-C05
  is mended in the report and not in the repairs.
- **C02, C03.** Past the first stretch of a map's chain, what could not be read is not said, and a placeholder does not replace what the base
  states.
- **C04.** A string object whose text looks like a header still makes an honest update a change nobody ranks.
- **C05, C06.** Two rows of the statement page name no font until the second patch lands; a number in a finding's words is not translated.
- **Held.** The reading back of a file written whole, the memory of the output intent, the ends of a chain, the stand-in for mode 3, and the
  sentences of a replaced profile. The draft's four doubts are sound or acceptable.
- **Landing.** The patch may be gated as it stands; `for-3392.patch` should follow soon.
- **Question.** None; Q2927 is unused.
- **Not covered.** What the review lists as not read.
- Four fix groups; G2 follows G4, with which it shares `to_unicode/unknown.rs`.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
