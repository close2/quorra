# 3455 — One list of what may be the object, read by somebody else

2026-12-27, `pdf-viewer-audit3455`, `round-3455` at `b8e422ab8`. A read-only audit; no code changed.

- **Subject.** Round 3444's answer to review 3454: one list of the places that may be a signed object, one rule for leaving it (ADR 10499).
- **Result.** [Review 3455](../reviews/3455-one-list-of-what-may-be-the-object-audit.md), `3455-C01` to `C09`: 6 high, 1 medium, 2 low.
- **C01, C02, C06.** The list is not asked where it should be: an update's entry that was not read, an entry that leads to a comment before
  the header, and a signed member that reads as null.
- **C03, C04, C05.** A place leaves the list without proof: the nearer place where the entry leads into the signed bytes, a string between two
  objects, and a damaged object stream with text like a header in its dictionary.
- **C07 to C09.** An `/N` stated twice, guards no test holds, and sentences that say more than the code.
- **Held.** The kinds of header on the list, `packed_at`'s bounds, the cost, and honest updates.
- **Landing.** The patch may be gated as it stands: the six highs are older than it, and it closes the five of review 3454.
- **Question.** None; Q2946 is unused.
- **Not covered.** What the review lists as not read.
- One fix group.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
